//! A secret in bytes that are not its text as it stands (`docs/SECURITY-MODEL.md`, "What counts as
//! secret text"): asked by the session of each file it takes in or lets out, and by Transfer.

use faraday_codec::readings;
use faraday_crypto::work::Compute;
use faraday_scan_part::{classify, text_holds_secret};

use crate::kind::{Exposure, exposure};

/// Costs a classification of each of the bytes' other readings (`faraday_codec::readings`: four, or
/// six where the bytes may be UTF-16, and one of the bytes as they are in lower case, each linear
/// in the file's length). Whether some other reading of `bytes` is a file anyone who has it can
/// use: without a byte-order mark, as UTF-16 of either order, as Latin-1, with stray bytes as
/// spaces, in lower case.
pub fn reads_otherwise_as_secret(c: &Compute, name: &str, bytes: &[u8]) -> bool {
    readings::readings(bytes)
        .iter()
        .any(|t| exposure(classify(c, name, t.as_bytes())) == Exposure::Secret)
}

/// Costs a `text_holds_secret` of the bytes read byte for byte, as UTF-8 and as Latin-1, where a
/// stretch of plain text stands among them; else a pass over them. Whether a plain text among other
/// bytes, a few odd ones before it or a UTF-16 mark it does not follow, holds a seed, a key or a
/// share. For bytes of no kind a reader names.
pub fn plain_among_holds_secret(c: &Compute, bytes: &[u8]) -> bool {
    readings::plain_among(bytes)
        .iter()
        .any(|t| text_holds_secret(c, t.as_str()))
}
