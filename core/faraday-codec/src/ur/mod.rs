//! BC-UR (Blockchain Commons uniform resources, BCR-2020-005): the
//! animated-QR transport every coordinator reads.
//!
//! `ur:crypto-psbt` (BCR-2020-006) wraps the binary PSBT in one CBOR byte
//! string; `ur:bytes` wraps arbitrary bytes the same way. A single-part UR
//! is `ur:<type>/<bytewords>`; a multi-part one is
//! `ur:<type>/<seq>-<count>/<bytewords>` where the parts are fountain-code
//! fragments, so a receiver that misses frames still finishes.
//!
//! The whole transport is here and nothing is pulled in for it:
//! [`bytewords`] is
//! BCR-2020-012's alphabet with its CRC-32, [`xoshiro`] the generator
//! that picks a part's fragments, [`fountain`] the parts themselves and
//! their CBOR, and this file the `ur:` text around them. SHA-256 comes
//! from `faraday-crypto`.

#![forbid(unsafe_code)]

pub(crate) mod bytewords;
mod fountain;
mod xoshiro;

use alloc::vec::Vec;
use core::fmt;
use faraday_text::{Text, text};
use zeroize::Zeroizing;

/// The UR type of a PSBT.
pub const PSBT_TYPE: &str = "crypto-psbt";
/// The UR type of raw bytes.
pub const BYTES_TYPE: &str = "bytes";

/// Most fragments a multi-part UR may claim.
///
/// The count comes out of the part's own text, and a decoder that
/// believes it reserves a slot per fragment before a single one has been
/// checked, so a one-code message can ask for as much memory as it likes.
/// The number is what the transport is for: a payload is split into
/// fragments of a few tens to a few hundred bytes, and a real transaction
/// can be long — a PSBT with a hundred inputs runs to several hundred
/// parts at those sizes,
/// and requiring the previous transaction of every SegWit v0 input makes
/// it longer still. 2048 parts is 40 KiB of the smallest fragments and
/// under 1 MiB of the largest: room for any transaction a person scans
/// frame by frame, and still a bound on what a message claiming millions
/// of parts can reserve.
pub const MAX_FRAGMENTS: usize = 2048;

/// What a UR string, a part or a message failed on.
///
/// Internal: every one of these reaches the caller as an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// A letter pair that is not a byteword.
    InvalidWord,
    /// The bytewords CRC-32 does not match the payload.
    InvalidChecksum,
    /// An odd number of characters, which cannot be letter pairs.
    InvalidLength,
    /// The payload is not ASCII.
    NonAscii,
    /// The part is not the CBOR array BCR-2020-005 specifies.
    Cbor,
    /// The part carries no data, no fragments or no message.
    EmptyPart,
    /// Part sequence numbers start at 1.
    InvalidSequence,
    /// The part belongs to a different message than the ones before.
    InconsistentPart,
    /// More distinct parts arrived than a message of that many
    /// fragments takes to resolve; the decoder starts over.
    TooManyParts,
    /// The joined fragments are longer than the message and the excess
    /// is not zero padding.
    InvalidPadding,
    /// The joined message does not match the checksum the parts carry.
    MessageChecksum,
    /// A message must not be empty.
    EmptyMessage,
    /// A fragment length must be positive.
    InvalidFragmentLen,
    /// Not `ur:`.
    InvalidScheme,
    /// `ur:` with no type.
    TypeUnspecified,
    /// A type that is not ASCII letters, digits and `-`.
    InvalidCharacters,
    /// `<seq>-<count>` missing, unparseable or zero.
    InvalidIndices,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Fault::InvalidWord => "invalid word",
            Fault::InvalidChecksum => "invalid checksum",
            Fault::InvalidLength => "invalid length",
            Fault::NonAscii => "payload contains non-ASCII characters",
            Fault::Cbor => "invalid part encoding",
            Fault::EmptyPart => "expected non-empty part",
            Fault::InvalidSequence => "invalid sequence",
            Fault::InconsistentPart => "part is inconsistent with previous ones",
            Fault::TooManyParts => "too many parts for the message",
            Fault::InvalidPadding => "invalid padding",
            Fault::MessageChecksum => "invalid message checksum",
            Fault::EmptyMessage => "expected non-empty message",
            Fault::InvalidFragmentLen => "expected positive maximum fragment length",
            Fault::InvalidScheme => "invalid scheme",
            Fault::TypeUnspecified => "no type specified",
            Fault::InvalidCharacters => "type contains invalid characters",
            Fault::InvalidIndices => "invalid indices",
        })
    }
}

/// Why a UR could not be handled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Not `ur:` followed by a type and a payload.
    NotUr,
    /// Bad bytewords, checksum or indices.
    Malformed(Text),
    /// A part of a different type or message than the ones before.
    Mismatch,
    /// The payload is not a CBOR byte string.
    NotByteString,
    /// The message is empty.
    Empty,
    /// The part claims more fragments than [`MAX_FRAGMENTS`].
    TooManyParts,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotUr => f.write_str("not a UR"),
            Error::Malformed(e) => write!(f, "malformed UR: {}", e.as_str()),
            Error::Mismatch => f.write_str("UR part belongs to a different message"),
            Error::NotByteString => f.write_str("UR payload is not a byte string"),
            Error::Empty => f.write_str("UR message is empty"),
            Error::TooManyParts => f.write_str("UR claims too many parts"),
        }
    }
}

impl core::error::Error for Error {}

impl From<Fault> for Error {
    fn from(fault: Fault) -> Self {
        Error::Malformed(text!("{fault}"))
    }
}

impl Error {
    /// How a running scan reads a fault. A checksum that does not match
    /// and a part of another message are the same thing to a scanner:
    /// it is looking at a different code than the one it started on, and
    /// the caller restarts rather than reporting a broken UR.
    fn scanning(fault: Fault) -> Self {
        match fault {
            Fault::InvalidChecksum
            | Fault::InconsistentPart
            | Fault::MessageChecksum
            | Fault::TooManyParts
            | Fault::InvalidIndices => Error::Mismatch,
            other => Error::Malformed(text!("{other}")),
        }
    }
}

/// A decoded UR message.
pub enum Message {
    /// `ur:crypto-psbt`: the binary PSBT.
    Psbt(Zeroizing<Vec<u8>>),
    /// `ur:bytes`: the bytes.
    Bytes(Zeroizing<Vec<u8>>),
    /// Any other type, with its CBOR payload untouched.
    Other {
        /// The type, lower-case.
        ur_type: Text,
        /// The CBOR.
        cbor: Zeroizing<Vec<u8>>,
    },
}

impl core::fmt::Debug for Message {
    /// The variant and the length, never the bytes.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Message::Psbt(b) => write!(f, "Message::Psbt({} bytes)", b.len()),
            Message::Bytes(b) => write!(f, "Message::Bytes({} bytes)", b.len()),
            Message::Other { ur_type, cbor } => {
                write!(f, "Message::Other({}, {} bytes)", &**ur_type, cbor.len())
            }
        }
    }
}

impl Message {
    fn new(ur_type: &str, mut cbor: fountain::Wiped) -> Result<Self, Error> {
        Ok(match ur_type {
            PSBT_TYPE => Message::Psbt(Zeroizing::new(
                crate::cbor::byte_string(&cbor)
                    .map(<[u8]>::to_vec)
                    .map_err(|_| Error::NotByteString)?,
            )),
            BYTES_TYPE => Message::Bytes(Zeroizing::new(
                crate::cbor::byte_string(&cbor)
                    .map(<[u8]>::to_vec)
                    .map_err(|_| Error::NotByteString)?,
            )),
            other => Message::Other {
                ur_type: Text::of(other),
                cbor: Zeroizing::new(core::mem::take(&mut *cbor)),
            },
        })
    }
}

/// Whether `text` starts with `ur:` (any case).
pub fn is_ur(text: &str) -> bool {
    text.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("ur:"))
}

/// Whether a UR carries a whole message or one part of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The whole payload.
    SinglePart,
    /// One fountain part of it.
    MultiPart,
}

/// A UR type is ASCII letters, digits and `-`, and is not empty.
fn validate_type(ur_type: &str) -> Result<(), Fault> {
    if ur_type.is_empty()
        || !ur_type
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(Fault::InvalidCharacters);
    }
    Ok(())
}

/// A single-part UR of any registry type, `ur:<ur_type>/<bytewords>`: the
/// minimal bytewords of `cbor` with its CRC-32 (BCR-2020-005, -012), for
/// the types this crate has no encoder of its own for (Faraday's
/// `ur:crypto-account`). `ur_type` is letters, digits and `-`, as
/// [`Decoder`] requires of what it reads.
pub fn encode_single(ur_type: &str, cbor: &[u8]) -> Text {
    debug_assert!(validate_type(ur_type).is_ok(), "{ur_type}");
    let words = bytewords::encode(cbor);
    text!("ur:{ur_type}/{}", words.as_str())
}

/// The kind, type, payload and `<seq>-<count>` of one UR string.
type Decoded = (Kind, Text, fountain::Wiped, Option<(usize, usize)>);

fn decode_ur(text: &str) -> Result<Decoded, Fault> {
    let normalized: Text = text.chars().map(|c| c.to_ascii_lowercase()).collect();
    let body = normalized.strip_prefix("ur:").ok_or(Fault::InvalidScheme)?;
    let (ur_type, rest) = body.split_once('/').ok_or(Fault::TypeUnspecified)?;
    validate_type(ur_type)?;
    match rest.rsplit_once('/') {
        None => Ok((
            Kind::SinglePart,
            Text::of(ur_type),
            bytewords::decode(rest)?,
            None,
        )),
        Some((indices, payload)) => Ok((
            Kind::MultiPart,
            Text::of(ur_type),
            bytewords::decode(payload)?,
            Some(decode_indices(indices)?),
        )),
    }
}

fn decode_indices(indices: &str) -> Result<(usize, usize), Fault> {
    let (sequence, count) = indices.split_once('-').ok_or(Fault::InvalidIndices)?;
    let sequence: usize = sequence.parse().map_err(|_| Fault::InvalidIndices)?;
    let count: usize = count.parse().map_err(|_| Fault::InvalidIndices)?;
    if sequence == 0 || count == 0 {
        return Err(Fault::InvalidIndices);
    }
    Ok((sequence, count))
}

/// A single-part `ur:crypto-psbt`.
pub fn encode_psbt(psbt: &[u8]) -> Text {
    encode_single(
        PSBT_TYPE,
        &zeroize::Zeroizing::new(crate::cbor::bytes(psbt)),
    )
}

/// A single-part `ur:bytes`.
pub fn encode_bytes(bytes: &[u8]) -> Text {
    encode_single(
        BYTES_TYPE,
        &zeroize::Zeroizing::new(crate::cbor::bytes(bytes)),
    )
}

/// Decodes a single-part UR.
pub fn decode_single(text: &str) -> Result<Message, Error> {
    if !is_ur(text) {
        return Err(Error::NotUr);
    }
    let (kind, ur_type, cbor, _) = decode_ur(text)?;
    if kind != Kind::SinglePart {
        return Err(Error::NotUr);
    }
    Message::new(&ur_type, cbor)
}

fn ur_type_of(text: &str) -> Result<Text, Error> {
    if !is_ur(text) {
        return Err(Error::NotUr);
    }
    let ur_type = text[3..].split('/').next().unwrap_or("");
    if ur_type.is_empty() {
        return Err(Error::NotUr);
    }
    Ok(ur_type.chars().map(|c| c.to_ascii_lowercase()).collect())
}

/// The fragment count a multi-part part claims, read from the `<seq>-<count>`
/// segment of `ur:<type>/<seq>-<count>/<payload>`. `None` for anything
/// else, including a single-part UR, which carries no such segment.
fn claimed_count(text: &str) -> Option<usize> {
    let mut segments = text.get(3..)?.split('/');
    segments.next()?;
    let seq = segments.next()?;
    segments.next()?;
    let (_, count) = seq.split_once('-')?;
    count.parse().ok()
}

/// Emits the parts of an animated multi-part UR, endlessly: the first
/// `fragment_count` parts are the message in order, later ones are
/// fountain mixes, so a receiver that joins late still finishes.
pub struct Encoder {
    inner: fountain::Encoder,
    ur_type: &'static str,
}

impl Encoder {
    /// A `crypto-psbt` encoder with fragments of at most `fragment_len`
    /// bytes.
    pub fn psbt(psbt: &[u8], fragment_len: usize) -> Result<Self, Error> {
        Self::new(PSBT_TYPE, psbt, fragment_len)
    }

    /// A `bytes` encoder.
    pub fn bytes(bytes: &[u8], fragment_len: usize) -> Result<Self, Error> {
        Self::new(BYTES_TYPE, bytes, fragment_len)
    }

    fn new(ur_type: &'static str, payload: &[u8], fragment_len: usize) -> Result<Self, Error> {
        if payload.is_empty() {
            return Err(Error::Empty);
        }
        let framed = zeroize::Zeroizing::new(crate::cbor::bytes(payload));
        let inner = fountain::Encoder::new(&framed, fragment_len.max(1))?;
        Ok(Encoder { inner, ur_type })
    }

    /// Number of fragments the message was split into.
    pub const fn fragment_count(&self) -> usize {
        self.inner.fragment_count()
    }

    /// Parts emitted so far.
    pub const fn emitted(&self) -> usize {
        self.inner.current_sequence()
    }

    /// The next part, `ur:<type>/<seq>-<count>/…`.
    pub fn next_part(&mut self) -> Text {
        let mut part = self.inner.next_part();
        let cbor = zeroize::Zeroizing::new(part.cbor());
        let words = bytewords::encode(&cbor);
        let text = text!(
            "ur:{}/{}/{}",
            self.ur_type,
            part.sequence_id().as_str(),
            words.as_str()
        );
        zeroize::Zeroize::zeroize(&mut part.data);
        text
    }
}

/// Accumulates the parts of a multi-part UR (and accepts a single-part
/// one) until the message is complete. A message not taken out is wiped
/// when it is dropped, with the parts read.
#[derive(Default)]
pub struct Decoder {
    inner: Option<fountain::Decoder>,
    ur_type: Option<Text>,
    done: Option<Message>,
}

impl Decoder {
    /// An empty decoder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds one UR string. Single-part URs complete at once; multi-part
    /// ones accumulate. Returns whether the message is now complete. A
    /// part claiming more than [`MAX_FRAGMENTS`] fragments is refused
    /// before anything is decoded or reserved for it.
    pub fn receive(&mut self, text: &str) -> Result<bool, Error> {
        if self.done.is_some() {
            return Ok(true);
        }
        ur_type_of(text)?;
        // Before the part is decoded, because the count is what a
        // decoder sizes itself from.
        if claimed_count(text).is_some_and(|n| n > MAX_FRAGMENTS) {
            return Err(Error::TooManyParts);
        }
        let (kind, ur_type, payload, indices) = decode_ur(text).map_err(Error::scanning)?;
        if kind == Kind::SinglePart {
            if self.inner.is_some() {
                return Err(Error::Mismatch);
            }
            self.done = Some(Message::new(&ur_type, payload)?);
            return Ok(true);
        }
        if self.ur_type.as_ref().is_some_and(|seen| seen != &ur_type) {
            return Err(Error::Mismatch);
        }
        let part = fountain::Part::from_cbor(&payload).map_err(Error::scanning)?;
        let (sequence, count) = indices.ok_or(Error::Mismatch)?;
        if part.sequence != sequence || part.sequence_count != count {
            return Err(Error::Mismatch);
        }
        let inner = self.inner.get_or_insert_with(fountain::Decoder::default);
        inner.receive(part).map_err(Error::scanning)?;
        if self.ur_type.is_none() {
            self.ur_type = Some(ur_type.clone());
        }
        if inner.complete() {
            let cbor = match inner.message() {
                Ok(Some(cbor)) => cbor,
                Ok(None) => return Err(Error::Empty),
                Err(e) => {
                    // A message that fails its checksum or padding is
                    // dropped, so the next part starts afresh.
                    self.inner = None;
                    self.ur_type = None;
                    return Err(Error::scanning(e));
                }
            };
            match Message::new(&ur_type, cbor) {
                Ok(message) => self.done = Some(message),
                Err(e) => {
                    // So is a message whose CBOR is not what its type
                    // holds.
                    self.inner = None;
                    self.ur_type = None;
                    return Err(e);
                }
            }
        }
        Ok(self.done.is_some())
    }

    /// `(fragments resolved, fragments in the message)`; `None` before
    /// any part arrived.
    pub fn progress(&self) -> Option<(usize, usize)> {
        if self.done.is_some() {
            let n = self.inner.as_ref().map_or(1, |d| d.fragment_count().max(1));
            return Some((n, n));
        }
        let d = self.inner.as_ref()?;
        Some((d.resolved_fragment_count().unwrap_or(0), d.fragment_count()))
    }

    /// The parts of a multi-part message not read yet, numbered from 1
    /// as the part numbers of its first frames are: the fragments the
    /// decoder has neither read nor worked out from mixtures. Empty
    /// before any part arrived and once the message is complete.
    pub fn missing(&self) -> Vec<usize> {
        match (&self.done, &self.inner) {
            (None, Some(d)) => d.missing().into_iter().map(|i| i + 1).collect(),
            _ => Vec::new(),
        }
    }

    /// The UR type seen so far.
    pub fn ur_type(&self) -> Option<Text> {
        match (&self.done, &self.ur_type) {
            (Some(Message::Psbt(_)), _) => Some(Text::of(PSBT_TYPE)),
            (Some(Message::Bytes(_)), _) => Some(Text::of(BYTES_TYPE)),
            (Some(Message::Other { ur_type, .. }), _) => Some(ur_type.clone()),
            (None, seen) => seen.clone(),
        }
    }

    /// Whether the message is complete.
    pub fn is_complete(&self) -> bool {
        self.done.is_some()
    }

    /// The message, once complete.
    pub fn message(&self) -> Option<&Message> {
        self.done.as_ref()
    }

    /// Takes the message out, once complete.
    pub fn into_message(mut self) -> Option<Message> {
        self.done.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ur::xoshiro::test_utils::make_message;

    /// A message as its type and bytes, to compare field by field.
    fn flat(m: &Message) -> (Text, Zeroizing<Vec<u8>>) {
        match m {
            Message::Psbt(b) => (Text::of(PSBT_TYPE), b.clone()),
            Message::Bytes(b) => (Text::of(BYTES_TYPE), b.clone()),
            Message::Other { ur_type, cbor } => (ur_type.clone(), cbor.clone()),
        }
    }

    fn want(ur_type: &str, bytes: &[u8]) -> (Text, Zeroizing<Vec<u8>>) {
        (Text::of(ur_type), Zeroizing::new(bytes.to_vec()))
    }

    /// Invariant: A UR message that fails its checksum is refused and the next good message is read by the same decoder.
    /// Regression: A refused message leaves the decoder holding its parts, so the scan is stuck until it starts over (main 40ded47d4).
    /// Owner: domain
    #[test]
    fn a_message_that_fails_its_checksum_does_not_stop_the_next_one() {
        let bad = fountain::Part {
            sequence: 1,
            sequence_count: 1,
            message_length: 3,
            checksum: 0,
            data: b"bad".to_vec().into(),
        };
        let text = text!("ur:bytes/1-1/{}", bytewords::encode(&bad.cbor()).as_str());
        let mut decoder = Decoder::new();
        assert!(decoder.receive(&text).is_err());
        let mut encoder = Encoder::bytes(b"a good message", 64).unwrap();
        assert_eq!(decoder.receive(&encoder.next_part()), Ok(true));
        assert!(decoder.is_complete());
    }

    /// Invariant: A UR message whose checked bytes are not a CBOR byte string is refused and the next good message is read.
    /// Regression: The decoder keeps a message it refused for its body, so the next one is mixed with it.
    /// Owner: domain
    #[test]
    fn a_message_that_is_not_a_byte_string_does_not_stop_the_next_one() {
        // 0x62 0x61 0x64 is the CBOR text "ad", not the byte string a
        // ur:bytes holds, under a checksum that matches.
        let data = b"bad".to_vec();
        let wrong = fountain::Part {
            sequence: 1,
            sequence_count: 1,
            message_length: data.len(),
            checksum: faraday_crypto::crc32(&data),
            data: data.into(),
        };
        let text = text!("ur:bytes/1-1/{}", bytewords::encode(&wrong.cbor()).as_str());
        let mut decoder = Decoder::new();
        assert_eq!(decoder.receive(&text), Err(Error::NotByteString));
        let mut encoder = Encoder::bytes(b"a good message", 64).unwrap();
        assert_eq!(decoder.receive(&encoder.next_part()), Ok(true));
        assert!(decoder.is_complete());
    }

    /// Invariant: The single-part and animated URs of BCR-2020-005 and its reference implementations encode and decode as published.
    /// Regression: A change to the fountain's part choice or the bytewords table makes codes other wallets cannot read.
    /// Owner: domain
    /// The single-part and multi-part URs BCR-2020-005 and the reference
    /// implementations produce for a seeded message. These are what
    /// Sparrow, Nunchuk and BlueWallet read and what they send.
    #[test]
    fn published_vectors() {
        // BCR-2020-005 §"CBOR": the seed example, untagged CBOR
        // a10150c7098580125e2ab0981253468b2dbc52 as ur:seed.
        let cbor = [
            0xa1, 0x01, 0x50, 0xc7, 0x09, 0x85, 0x80, 0x12, 0x5e, 0x2a, 0xb0, 0x98, 0x12, 0x53,
            0x46, 0x8b, 0x2d, 0xbc, 0x52,
        ];
        assert_eq!(
            encode_single("seed", &cbor),
            "ur:seed/oyadgdstaslplabghydrpfmkbggufgludprfgmamdpwmox"
        );
        let m = decode_single("ur:seed/oyadgdstaslplabghydrpfmkbggufgludprfgmamdpwmox").unwrap();
        assert_eq!(flat(&m), want("seed", &cbor));
        assert_eq!(
            decode_single("ur:bytes/iehsjyhspmwfwfia").unwrap_err(),
            Error::NotByteString,
            "raw bytes without a CBOR wrapper are not ur:bytes"
        );

        // A 50-byte message as one part.
        assert_eq!(
            encode_single(BYTES_TYPE, &crate::cbor::bytes(&make_message("Wolf", 50))),
            "ur:bytes/hdeymejtswhhylkepmykhhtsytsnoyoyaxaedsuttydmmhhpktpmsrjtgwdpfnsboxgwlbaawzuefywkdplrsrjynbvygabwjldapfcsdwkbrkch"
        );

        // The crypto-request example of BCR's ur-99-request-response.
        let request = [
            0xa2, 0x01, 0xd8, 0x25, 0x50, 0x02, 0x0c, 0x22, 0x3a, 0x86, 0xf7, 0x46, 0x46, 0x93,
            0xfc, 0x65, 0x0e, 0xf3, 0xca, 0xc0, 0x47, 0x02, 0xd9, 0x01, 0xf4, 0xa1, 0x01, 0xd9,
            0x02, 0x58, 0x58, 0x20, 0xe8, 0x24, 0x46, 0x7c, 0xaf, 0xfe, 0xaf, 0x3b, 0xbc, 0x3e,
            0x0c, 0xa0, 0x95, 0xe6, 0x60, 0xa9, 0xba, 0xd8, 0x0d, 0xdb, 0x6a, 0x91, 0x94, 0x33,
            0xa3, 0x71, 0x61, 0x90, 0x8b, 0x9a, 0x39, 0x86,
        ];
        assert_eq!(
            encode_single("crypto-request", &request),
            "ur:crypto-request/oeadtpdagdaobncpftlnylfgfgmuztihbawfsgrtflaotaadwkoyadtaaohdhdcxvsdkfgkepezepefrrffmbnnbmdvahnptrdtpbtuyimmemweootjshsmhlunyeslnameyhsdi"
        );

        // The 256-byte message as an animated ur:bytes stream, twenty
        // parts over nine fragments: the first nine are the fragments,
        // the rest fountain mixes.
        let mut encoder = Encoder::bytes(&make_message("Wolf", 256), 30).unwrap();
        assert_eq!(encoder.fragment_count(), 9);
        let expected = [
            "ur:bytes/1-9/lpadascfadaxcywenbpljkhdcahkadaemejtswhhylkepmykhhtsytsnoyoyaxaedsuttydmmhhpktpmsrjtdkgslpgh",
            "ur:bytes/2-9/lpaoascfadaxcywenbpljkhdcagwdpfnsboxgwlbaawzuefywkdplrsrjynbvygabwjldapfcsgmghhkhstlrdcxaefz",
            "ur:bytes/3-9/lpaxascfadaxcywenbpljkhdcahelbknlkuejnbadmssfhfrdpsbiegecpasvssovlgeykssjykklronvsjksopdzmol",
            "ur:bytes/4-9/lpaaascfadaxcywenbpljkhdcasotkhemthydawydtaxneurlkosgwcekonertkbrlwmplssjtammdplolsbrdzcrtas",
            "ur:bytes/5-9/lpahascfadaxcywenbpljkhdcatbbdfmssrkzmcwnezelennjpfzbgmuktrhtejscktelgfpdlrkfyfwdajldejokbwf",
            "ur:bytes/6-9/lpamascfadaxcywenbpljkhdcackjlhkhybssklbwefectpfnbbectrljectpavyrolkzczcpkmwidmwoxkilghdsowp",
            "ur:bytes/7-9/lpatascfadaxcywenbpljkhdcavszmwnjkwtclrtvaynhpahrtoxmwvwatmedibkaegdosftvandiodagdhthtrlnnhy",
            "ur:bytes/8-9/lpayascfadaxcywenbpljkhdcadmsponkkbbhgsoltjntegepmttmoonftnbuoiyrehfrtsabzsttorodklubbuyaetk",
            "ur:bytes/9-9/lpasascfadaxcywenbpljkhdcajskecpmdckihdyhphfotjojtfmlnwmadspaxrkytbztpbauotbgtgtaeaevtgavtny",
            "ur:bytes/10-9/lpbkascfadaxcywenbpljkhdcahkadaemejtswhhylkepmykhhtsytsnoyoyaxaedsuttydmmhhpktpmsrjtwdkiplzs",
            "ur:bytes/11-9/lpbdascfadaxcywenbpljkhdcahelbknlkuejnbadmssfhfrdpsbiegecpasvssovlgeykssjykklronvsjkvetiiapk",
            "ur:bytes/12-9/lpbnascfadaxcywenbpljkhdcarllaluzmdmgstospeyiefmwejlwtpedamktksrvlcygmzemovovllarodtmtbnptrs",
            "ur:bytes/13-9/lpbtascfadaxcywenbpljkhdcamtkgtpknghchchyketwsvwgwfdhpgmgtylctotzopdrpayoschcmhplffziachrfgd",
            "ur:bytes/14-9/lpbaascfadaxcywenbpljkhdcapazewnvonnvdnsbyleynwtnsjkjndeoldydkbkdslgjkbbkortbelomueekgvstegt",
            "ur:bytes/15-9/lpbsascfadaxcywenbpljkhdcaynmhpddpzmversbdqdfyrehnqzlugmjzmnmtwmrouohtstgsbsahpawkditkckynwt",
            "ur:bytes/16-9/lpbeascfadaxcywenbpljkhdcawygekobamwtlihsnpalnsghenskkiynthdzotsimtojetprsttmukirlrsbtamjtpd",
            "ur:bytes/17-9/lpbyascfadaxcywenbpljkhdcamklgftaxykpewyrtqzhydntpnytyisincxmhtbceaykolduortotiaiaiafhiaoyce",
            "ur:bytes/18-9/lpbgascfadaxcywenbpljkhdcahkadaemejtswhhylkepmykhhtsytsnoyoyaxaedsuttydmmhhpktpmsrjtntwkbkwy",
            "ur:bytes/19-9/lpbwascfadaxcywenbpljkhdcadekicpaajootjzpsdrbalpeywllbdsnbinaerkurspbncxgslgftvtsrjtksplcpeo",
            "ur:bytes/20-9/lpbbascfadaxcywenbpljkhdcayapmrleeleaxpasfrtrdkncffwjyjzgyetdmlewtkpktgllepfrltataztksmhkbot",
        ];
        for (index, e) in expected.into_iter().enumerate() {
            assert_eq!(encoder.emitted(), index);
            assert_eq!(encoder.next_part(), e);
        }
    }

    /// Invariant: The animated parts recorded from the reference UR crate are made the same, at the shortest, middle and longest fragment lengths.
    /// Regression: The encoder's fragment split or mixing seed drifts from the reference crate once it is gone.
    /// Owner: domain
    /// Streams the `ur` 0.5.2 crate produced for a payload that is not
    /// one of the specification's, recorded here so that the match is
    /// asserted for good once that crate is gone. Fragment lengths 20,
    /// 60 and 400 are the ends and the middle of the range a QR code
    /// carries.
    #[test]
    fn parts_recorded_from_the_reference_crate() {
        let payload: Vec<u8> = (0..120u32).map(|i| (i * 37 % 251) as u8).collect();

        let mut e = Encoder::psbt(&payload, 20).unwrap();
        assert_eq!(e.fragment_count(), 7);
        for expected in [
            "ur:crypto-psbt/1-7/lpadatcskncyjyrthdztgmhdksaedagejlmwrhueaydpgmktnssevabeecfrfwesgw",
            "ur:crypto-psbt/2-7/lpaoatcskncyjyrthdztgmhtlboxsowycsfsidltpsttyncxfeimmyqztahesskswn",
            "ur:crypto-psbt/3-7/lpaxatcskncyjyrthdztgmaxdegtjpmsrfvybddygoknnesswlbwethllfkgdssbch",
            "ur:crypto-psbt/4-7/lpaaatcskncyjyrthdztgmossfwncwfzihlepetyytcnfdjnmorluoamdnswswfeox",
            "ur:crypto-psbt/5-7/lpahatcskncyjyrthdztgmgdkpnyrsvebaeohdkioestwpcmfrhnlppktkbdttdsqz",
            "ur:crypto-psbt/6-7/lpamatcskncyjyrthdztgmwkckfxislgprtsaddsgrjomdrdurasdmgukspfemsths",
            "ur:crypto-psbt/7-7/lpatatcskncyjyrthdztgmntsavdbyenhplaonsgwscffmialoaeaeaeaefwsneypa",
            "ur:crypto-psbt/8-7/lpayatcskncyjyrthdztgmgdkpnyrsvebaeohdkioestwpcmfrhnlppktkadcestec",
            "ur:crypto-psbt/9-7/lpasatcskncyjyrthdztgmhtwtsektgdkiprneetwlfhhddatnosrtcmstgdiebndw",
        ] {
            assert_eq!(e.next_part(), expected);
        }

        let mut e = Encoder::psbt(&payload, 60).unwrap();
        assert_eq!(e.fragment_count(), 3);
        for expected in [
            "ur:crypto-psbt/1-3/lpadaxcskncyjyrthdzthddthdksaedagejlmwrhueaydpgmktnssevabeechtlboxsowycsfsidltpsttyncxfeimmyqztaaxdegtjpmsaocxkise",
            "ur:crypto-psbt/2-3/lpaoaxcskncyjyrthdzthddtrfvybddygoknnesswlbwethllfossfwncwfzihlepetyytcnfdjnmorluoamdngdkpnyrsvebaeohdkioepspdnsws",
            "ur:crypto-psbt/3-3/lpaxaxcskncyjyrthdzthddtstwpcmfrhnlppktkwkckfxislgprtsaddsgrjomdrdurasdmguksntsavdbyenhplaonsgwscffmialoaesftersrk",
            "ur:crypto-psbt/4-3/lpaaaxcskncyjyrthdzthddtkgbtcabdeczmecbdcabtkgecbsbzcwwtfsbdbzctbzbdwtbtcwbzbskpfrchcabdykfhkpbdchbtfrykoeyttdtpjk",
            "ur:crypto-psbt/5-3/lpahaxcskncyjyrthdzthddtcnkpcadmlbmhoyprsrahhfioksldtncmdpfmgwhnpasackbzdsktlotawdvyfsglnepfsetdbbdakolteckttlghwe",
            "ur:crypto-psbt/6-3/lpamaxcskncyjyrthdzthddtkgbtcabdeczmecbdcabtkgecbsbzcwwtfsbdbzctbzbdwtbtcwbzbskpfrchcabdykfhkpbdchbtfrykoedrgrcxin",
            "ur:crypto-psbt/7-3/lpataxcskncyjyrthdzthddtrfvybddygoknnesswlbwethllfossfwncwfzihlepetyytcnfdjnmorluoamdngdkpnyrsvebaeohdkioerhdsmtms",
            "ur:crypto-psbt/8-3/lpayaxcskncyjyrthdzthddtrfvybddygoknnesswlbwethllfossfwncwfzihlepetyytcnfdjnmorluoamdngdkpnyrsvebaeohdkioeltqzloct",
            "ur:crypto-psbt/9-3/lpasaxcskncyjyrthdzthddtvenlbdbzctbzbdkiemcwbzbsykfrbtchbdkpfhykbdcachfrkpbsbzcwbtwtbdbzctbzbdfsbtcwbzbsecasqdaaly",
        ] {
            assert_eq!(e.next_part(), expected);
        }

        // A payload that fits one fragment still animates: every part is
        // the whole message, and a receiver finishes on the first.
        let mut e = Encoder::bytes(&payload, 400).unwrap();
        assert_eq!(e.fragment_count(), 1);
        assert_eq!(
            e.next_part(),
            "ur:bytes/1-1/lpadadcskncyjyrthdzthdknhdksaedagejlmwrhueaydpgmktnssevabeechtlboxsowycsfsidltpsttyncxfeimmyqztaaxdegtjpmsrfvybddygoknnesswlbwethllfossfwncwfzihlepetyytcnfdjnmorluoamdngdkpnyrsvebaeohdkioestwpcmfrhnlppktkwkckfxislgprtsaddsgrjomdrdurasdmguksntsavdbyenhplaonsgwscffmialolschsann"
        );

        assert_eq!(
            encode_psbt(&payload),
            "ur:crypto-psbt/hdksaedagejlmwrhueaydpgmktnssevabeechtlboxsowycsfsidltpsttyncxfeimmyqztaaxdegtjpmsrfvybddygoknnesswlbwethllfossfwncwfzihlepetyytcnfdjnmorluoamdngdkpnyrsvebaeohdkioestwpcmfrhnlppktkwkckfxislgprtsaddsgrjomdrdurasdmguksntsavdbyenhplaonsgwscffmialojyrthdzt"
        );
        assert_eq!(
            flat(&decode_single(&encode_psbt(&payload)).unwrap()),
            want(PSBT_TYPE, &payload)
        );
    }

    /// Invariant: A UR's bytes are wrapped as a CBOR byte string of the right length form.
    /// Regression: The byte-string header is written in one length form only, so a long message's header is wrong.
    /// Owner: domain
    #[test]
    fn cbor_byte_strings() {
        assert_eq!(crate::cbor::bytes(b""), alloc::vec![0x40]);
        assert_eq!(crate::cbor::bytes(b"ab"), alloc::vec![0x42, b'a', b'b']);
        let long = alloc::vec![7u8; 300];
        let c = crate::cbor::bytes(&long);
        assert_eq!(&c[..3], &[0x59, 0x01, 0x2c]);
        assert_eq!(crate::cbor::byte_string(&c).unwrap(), long);
        let mid = alloc::vec![1u8; 100];
        assert_eq!(crate::cbor::bytes(&mid)[..2], [0x58, 100]);
        assert_eq!(
            crate::cbor::byte_string(&[0x42, 1]).unwrap_err(),
            crate::cbor::Malformed
        );
        assert_eq!(
            crate::cbor::byte_string(&[0xa1, 1, 2]).unwrap_err(),
            crate::cbor::Malformed
        );
    }

    /// Invariant: A PSBT sent as a single-part crypto-psbt UR comes back as the same bytes.
    /// Regression: The PSBT type's CBOR wrapping differs between the encoder and the decoder.
    /// Owner: domain
    #[test]
    fn psbt_single_part_round_trip() {
        let psbt = b"psbt\xff\x01\x00\x02\x03";
        let text = encode_psbt(psbt);
        assert!(text.starts_with("ur:crypto-psbt/"));
        assert_eq!(flat(&decode_single(&text).unwrap()), want(PSBT_TYPE, psbt));
        assert_eq!(
            flat(&decode_single(&Text::ascii_uppercase(&text)).unwrap()),
            want(PSBT_TYPE, psbt)
        );
        let mut d = Decoder::new();
        assert!(d.receive(&text).unwrap());
        assert_eq!(d.progress(), Some((1, 1)));
        assert_eq!(d.message().map(flat), Some(want(PSBT_TYPE, psbt)));
        let b = encode_bytes(b"data");
        assert_eq!(flat(&decode_single(&b).unwrap()), want(BYTES_TYPE, b"data"));
        assert!(is_ur("UR:BYTES/x") && !is_ur("bytes"));
        assert_eq!(decode_single("bytes/x").unwrap_err(), Error::NotUr);
    }

    /// Invariant: An animated UR decodes from parts out of order and with losses, and a part of another message is a mismatch, not a crash.
    /// Regression: The decoder expects parts in order, or panics on a part whose message differs.
    /// Owner: domain
    #[test]
    fn multi_part_out_of_order_and_with_losses() {
        let psbt: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
        let mut e = Encoder::psbt(&psbt, 200).unwrap();
        let n = e.fragment_count();
        assert_eq!(n, 6, "1005 CBOR bytes in 200-byte fragments");
        let parts: Vec<Text> = (0..12 * n).map(|_| e.next_part()).collect();
        assert!(parts[0].starts_with("ur:crypto-psbt/1-6/"));
        assert_eq!(e.emitted(), 12 * n);

        // Pure parts in reverse order.
        let mut d = Decoder::new();
        for (i, p) in parts[..n].iter().rev().enumerate() {
            let done = d.receive(p).unwrap();
            assert_eq!(done, i + 1 == n);
            assert_eq!(d.progress(), Some((i + 1, n)));
        }
        assert_eq!(d.message().map(flat), Some(want(PSBT_TYPE, &psbt)));
        assert_eq!(d.ur_type().as_deref(), Some("crypto-psbt"));

        // Every other part, skipping half: fountain mixes fill the gaps.
        let mut d = Decoder::new();
        let mut done = false;
        for p in parts.iter().skip(1).step_by(2) {
            done = d.receive(p).unwrap();
            if done {
                break;
            }
        }
        assert!(done, "completed from mixed parts");
        assert_eq!(
            d.into_message().as_ref().map(flat),
            Some(want(PSBT_TYPE, &psbt))
        );

        // A part of another message is a mismatch, not a crash.
        let other: Vec<u8> = (0..1000u32).map(|i| (i * 3 % 251) as u8).collect();
        let mut e2 = Encoder::psbt(&other, 200).unwrap();
        let foreign = e2.next_part();
        let mut d = Decoder::new();
        d.receive(&parts[0]).unwrap();
        assert_eq!(d.receive(&foreign).unwrap_err(), Error::Mismatch);
        let mut b = Encoder::bytes(b"hello", 2).unwrap();
        let bp = b.next_part();
        assert_eq!(d.receive(&bp).unwrap_err(), Error::Mismatch);
        assert!(!d.is_complete());
        assert!(matches!(Encoder::psbt(b"", 10), Err(Error::Empty)));
    }

    /// Invariant: An animated UR decodes whether a scan hands its parts back in upper or lower case.
    /// Regression: The decoder compares the type and bytewords in lower case only, so an alphanumeric QR's parts are refused.
    /// Owner: domain
    /// Every part a coordinator sends is upper case inside a QR code,
    /// and a scan may hand back either case.
    #[test]
    fn a_stream_decodes_in_either_case() {
        let message = b"Ten chars!";
        let mut e = Encoder::bytes(message, 5).unwrap();
        let mut d = Decoder::new();
        for _ in 0..e.fragment_count() {
            d.receive(&Text::ascii_uppercase(&e.next_part())).unwrap();
        }
        assert_eq!(
            d.into_message().as_ref().map(flat),
            Some(want(BYTES_TYPE, message))
        );
    }

    /// Invariant: Strings that are not a usable UR, a part whose header disagrees with its CBOR among them, are refused.
    /// Regression: A part's header is trusted over its own CBOR, or a single-part UR is mixed into a started stream.
    /// Owner: domain
    /// The strings a scanner sees that are not a UR it can use.
    #[test]
    fn strings_that_are_not_a_usable_ur() {
        for bad in [
            "uhr:bytes/aeadaolazmjendeoti",
            "ur:aeadaolazmjendeoti",
            "ur:bytes#4/aeadaolazmjendeoti",
            "ur:/aeadaolazmjendeoti",
            "ur:bytes/1-1a/aeadaolazmjendeoti",
            "ur:bytes/0-1/aeadaolazmjendeoti",
            "ur:bytes/1-0/aeadaolazmjendeoti",
            "ur:bytes/1-1/toomuch/aeadaolazmjendeoti",
        ] {
            assert!(Decoder::new().receive(bad).is_err(), "accepted {bad}");
        }
        // A part whose header disagrees with its own CBOR.
        let mut e = Encoder::bytes(b"Ten chars!", 5).unwrap();
        let tampered = Text::replaced(&e.next_part(), "/1-", "/2-");
        assert_eq!(
            Decoder::new().receive(&tampered).unwrap_err(),
            Error::Mismatch
        );
        // A single-part UR after a multi-part one has started.
        let mut d = Decoder::new();
        d.receive(&e.next_part()).unwrap();
        assert_eq!(
            d.receive(&encode_bytes(b"data")).unwrap_err(),
            Error::Mismatch
        );
    }

    /// Invariant: A UR part claiming more fragments than the transport can carry is refused before memory is set aside for them.
    /// Regression: The decoder commits memory for every fragment a hostile part claims before any part is checked.
    /// Owner: domain
    /// A hostile code can claim any number of fragments it likes, and a
    /// receiver that believes it commits memory for every one of them
    /// before a single part has been checked.
    #[test]
    fn a_part_claiming_more_parts_than_the_transport_carries_is_refused() {
        let psbt: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
        let mut e = Encoder::psbt(&psbt, 200).unwrap();
        let part = e.next_part();
        let payload = part.rsplit('/').next().unwrap();

        let mut d = Decoder::new();
        assert_eq!(
            d.receive(&text!("ur:crypto-psbt/1-100000/{payload}")),
            Err(Error::TooManyParts)
        );
        assert!(!d.is_complete());
        assert_eq!(d.progress(), None, "nothing was started for it");

        // The real run of the same message is unaffected.
        let n = e.fragment_count();
        let mut d = Decoder::new();
        assert!(d.receive(&part).is_ok());
        for _ in 1..n {
            d.receive(&e.next_part()).unwrap();
        }
        assert_eq!(d.message().map(flat), Some(want(PSBT_TYPE, &psbt)));
    }
}
