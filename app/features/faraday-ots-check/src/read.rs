//! What a proof, a header and a digest are read from: `main`'s `ots_check/mod.rs` rules.

use faraday_crypto::work::Compute;
use faraday_kernel::Public;
use faraday_ots::{Error, HashOp, Header, Network, Outcome, Proof};
use faraday_port::Text;

use crate::state::{BlockFacts, FileGiven, Item, ResultShown, Verdict};

/// The most attestation lines the Result lists.
pub(crate) const MAX_LINES: usize = 12;
/// The longest hex text a field takes, with room for spaces.
pub(crate) const FIELD_CHARS: usize = 400;
/// The size of a file from which its hash is a job.
pub(crate) const JOB_BYTES: usize = 3 << 20;

/// A hash, as the proof's operations name it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum HashName {
    /// SHA-1.
    Sha1,
    /// RIPEMD-160.
    Ripemd160,
    /// SHA-256.
    Sha256,
    /// Keccak-256.
    Keccak256,
}

impl HashName {
    pub(crate) fn of(op: HashOp) -> HashName {
        match op {
            HashOp::Sha1 => HashName::Sha1,
            HashOp::Ripemd160 => HashName::Ripemd160,
            HashOp::Sha256 => HashName::Sha256,
            HashOp::Keccak256 => HashName::Keccak256,
        }
    }

    pub(crate) fn op(self) -> HashOp {
        match self {
            HashName::Sha1 => HashOp::Sha1,
            HashName::Ripemd160 => HashOp::Ripemd160,
            HashName::Sha256 => HashOp::Sha256,
            HashName::Keccak256 => HashOp::Keccak256,
        }
    }
}

/// Why a proof, a header or a digest is refused, or a file cannot be used.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Why {
    /// The proof's version is not one that is read.
    Version(u8),
    /// The proof is larger than is read.
    ProofTooLarge,
    /// The proof has more entries than is read.
    TooManyEntries,
    /// The proof asks for more work than is done.
    TooMuchWork,
    /// The file does not begin with the proof's magic bytes.
    BadMagic,
    /// The proof ends before it is complete.
    Truncated,
    /// Bytes follow the end of the proof.
    TrailingBytes,
    /// The hash the proof names for the file is not a file hash.
    BadFileHashOp,
    /// The proof names Keccak-256 as the file's hash.
    FileHashKeccak256,
    /// An operation is repeated where it may not be.
    RepeatedOperation,
    /// The proof holds an operation that is not known.
    UnknownOp,
    /// An operation's argument is empty.
    EmptyArgument,
    /// An operation's argument is too long.
    ArgumentTooLong,
    /// An operation's result is too long.
    ResultTooLong,
    /// The proof nests deeper than is read.
    TooDeep,
    /// A number in the proof is too long.
    VaruintTooLong,
    /// A block height in the proof is too large.
    HeightTooLarge,
    /// An attestation's payload is too long.
    PayloadTooLong,
    /// Bytes follow an attestation's payload.
    PayloadTrailingBytes,
    /// A calendar address is too long.
    UriTooLong,
    /// A calendar address is not valid.
    UriInvalid,
    /// The header is not 80 bytes.
    HeaderLength,
    /// The header's target is not valid.
    HeaderTarget,
    /// The header's target is easier than the network allows.
    HeaderTargetTooEasy,
    /// The header does not carry the work its target asks.
    HeaderWork,
    /// The text is not a block header.
    NotAHeader,
    /// The text is not a hash.
    NotAHash,
    /// The file is no longer held (new: `main` kept the file's bytes).
    FileGone,
    /// A network the header cannot be checked for (new: fails closed).
    UnknownNetwork,
}

impl From<Error> for Why {
    fn from(e: Error) -> Why {
        match e {
            Error::NotVersion1(v) => Why::Version(v),
            Error::ProofTooLarge => Why::ProofTooLarge,
            Error::TooManyEntries => Why::TooManyEntries,
            Error::TooMuchWork => Why::TooMuchWork,
            Error::BadMagic => Why::BadMagic,
            Error::Truncated => Why::Truncated,
            Error::TrailingBytes => Why::TrailingBytes,
            Error::BadFileHashOp => Why::BadFileHashOp,
            Error::FileHashKeccak256 => Why::FileHashKeccak256,
            Error::RepeatedOperation => Why::RepeatedOperation,
            Error::UnknownOp => Why::UnknownOp,
            Error::EmptyArgument => Why::EmptyArgument,
            Error::ArgumentTooLong => Why::ArgumentTooLong,
            Error::ResultTooLong => Why::ResultTooLong,
            Error::TooDeep => Why::TooDeep,
            Error::VaruintTooLong => Why::VaruintTooLong,
            Error::HeightTooLarge => Why::HeightTooLarge,
            Error::PayloadTooLong => Why::PayloadTooLong,
            Error::PayloadTrailingBytes => Why::PayloadTrailingBytes,
            Error::UriTooLong => Why::UriTooLong,
            Error::UriInvalid => Why::UriInvalid,
            Error::HeaderLength => Why::HeaderLength,
            Error::HeaderTarget => Why::HeaderTarget,
            Error::HeaderTargetTooEasy => Why::HeaderTargetTooEasy,
            Error::HeaderWork => Why::HeaderWork,
        }
    }
}

/// A header in a file or a code: 80 bytes as they are when `raw_ok`, or their hex. Typed text
/// is always hex: 80 typed characters are text.
pub(crate) fn header_bytes(bytes: &[u8], raw_ok: bool) -> Option<Vec<u8>> {
    if raw_ok && bytes.len() == 80 {
        return Some(bytes.to_vec());
    }
    unhex(std::str::from_utf8(bytes).ok()?, 80)
}

/// The bytes `text` writes in hex when there are `len` of them: pairs of `0-9a-fA-F`, with
/// spaces or line breaks only between pairs.
pub(crate) fn unhex(text: &str, len: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
    let mut high: Option<u8> = None;
    for b in text.bytes() {
        if b.is_ascii_whitespace() {
            if high.is_some() {
                return None;
            }
            continue;
        }
        let d = (b as char).to_digit(16)? as u8;
        match high.take() {
            None => high = Some(d),
            Some(h) => {
                if out.len() == len {
                    return None;
                }
                out.push(h << 4 | d);
            }
        }
    }
    (high.is_none() && out.len() == len).then_some(out)
}

/// The SHA-256 a file's text writes: exactly 64 hex characters, with whitespace around them.
pub(crate) fn hex_text_digest(bytes: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(bytes).ok()?.trim();
    if text.len() != 64 {
        return None;
    }
    unhex(text, 32)
}

/// The network a header is checked for, from the mode's network name; none refuses.
pub(crate) fn network_of(name: &str) -> Option<Network> {
    match name {
        "mainnet" => Some(Network::Mainnet),
        "testnet" => Some(Network::Testnet3),
        "signet" => Some(Network::Signet),
        "regtest" => Some(Network::Regtest),
        _ => None,
    }
}

fn hex(b: &[u8]) -> Text {
    faraday_crypto::hex::encode_string(b)
}

/// Costs the proof's walk (`Proof::verify`): what the three given say.
pub(crate) fn shown(c: &Compute, proof: &Proof, file: &FileGiven, header: &Header) -> ResultShown {
    if file.differs {
        return ResultShown {
            verdict: Verdict::FileDiffers,
            block: None,
            items: vec![],
        };
    }
    let Some(digest) = file.digest(proof.file_op()) else {
        return ResultShown {
            verdict: Verdict::NeedsFile,
            block: None,
            items: vec![Item::NeedsFile(HashName::of(proof.file_op()))],
        };
    };
    let report = proof.verify(c, digest, header);
    if !report.file_matches {
        return ResultShown {
            verdict: Verdict::FileDiffers,
            block: None,
            items: vec![],
        };
    }
    let mut block = None;
    let mut items = Vec::new();
    let mut more = 0usize;
    let counted = |o: &&Outcome| matches!(o, Outcome::BitcoinMatched { .. });
    for o in report
        .paths
        .iter()
        .filter(counted)
        .chain(report.paths.iter().filter(|o| !counted(o)))
    {
        if let Outcome::BitcoinMatched {
            block_hash,
            height,
            time,
        } = o
            && block.is_none()
        {
            block = Some(BlockFacts {
                hash: *block_hash,
                height: *height,
                time: *time,
            });
            continue;
        }
        if items.len() >= MAX_LINES {
            more += 1;
            continue;
        }
        items.push(match o {
            Outcome::BitcoinMatched { height, .. } => Item::CountedAlso(*height),
            Outcome::BitcoinMismatch { height } => Item::Mismatch(*height),
            Outcome::BitcoinNotCounted {
                height,
                op,
                reaches_header,
            } => Item::NotCounted {
                height: *height,
                op: HashName::of(*op),
                reaches: *reaches_header,
            },
            Outcome::Pending { uri } => Item::Pending(Text::of(uri)),
            Outcome::Litecoin { height } => Item::Litecoin(*height),
            Outcome::Ethereum { height } => Item::Ethereum(*height),
            Outcome::Unknown { tag } => Item::Unknown(*tag),
        });
    }
    if more > 0 {
        items.push(Item::More(more));
    }
    ResultShown {
        verdict: if report.committed() {
            if file.from_text {
                Verdict::CommittedDigest
            } else {
                Verdict::Committed
            }
        } else {
            Verdict::NotCommitted
        },
        block,
        items,
    }
}

pub(crate) fn parse_header(network: Network, bytes: &[u8]) -> Result<Header, Why> {
    Header::parse(network, bytes).map_err(Why::from)
}

pub(crate) fn hex_of(b: &[u8]) -> Text {
    hex(b)
}
