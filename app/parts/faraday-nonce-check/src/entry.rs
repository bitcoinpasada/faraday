//! The nonce history's entries of a signature and of a MuSig2 partial signature that verified
//! (`main`'s `NonceEntry::of_signature` and `of_partial`).

use faraday_crypto::work::Compute;
use faraday_kernel::vaults::NonceEntry;
use faraday_psbt::musig::VerifiedPartial;
use faraday_psbt::verify::{SigKey, SignaturePresent, Verdict};
use faraday_psbt::{Inspection, Psbt};
use faraday_text::Text;

/// The entry of a signature that verified; `None` for any other row, or one whose key or
/// nonce does not read.
#[must_use]
pub fn entry_of_signature(sig: &SignaturePresent) -> Option<NonceEntry> {
    let (Verdict::Valid, Some(msg)) = (sig.verdict, sig.message) else {
        return None;
    };
    let key: [u8; 32] = match &sig.key {
        SigKey::Ecdsa(pk) => pk.inner.serialize()[1..33].try_into().ok()?,
        SigKey::Schnorr(x) => x.serialize(),
        SigKey::Unknown => return None,
    };
    let r: [u8; 32] = sig.nonce_point().try_into().ok()?;
    Some(NonceEntry { key, r, msg })
}

/// The entry of a MuSig2 partial signature that verified: the participant's x, the x of its
/// first public nonce point, and the round.
#[must_use]
pub fn entry_of_partial(p: &VerifiedPartial) -> NonceEntry {
    let mut key = [0u8; 32];
    key.copy_from_slice(&p.participant.serialize()[1..33]);
    NonceEntry {
        key,
        r: p.nonce_x,
        msg: p.round,
    }
}

/// How a partial signature's participant is named: the first eight hex characters of its x.
#[must_use]
pub fn partial_name(p: &VerifiedPartial) -> Text {
    let hex = b"0123456789abcdef";
    p.participant.serialize()[1..33]
        .iter()
        .flat_map(|b| {
            [
                hex[usize::from(b >> 4)] as char,
                hex[usize::from(b & 15)] as char,
            ]
        })
        .take(8)
        .collect()
}

/// Costs a signature verification and an aggregate nonce per MuSig2 input that carries
/// partial signatures. The partial signatures of `psbt` that verify, as entries by input and
/// the participant's name, for `NonceCheck::partials`; `inspection` is the spend's.
#[must_use]
pub fn partial_entries(
    c: &Compute,
    psbt: &Psbt,
    inspection: &Inspection,
) -> Vec<(usize, Text, NonceEntry)> {
    let mut out = Vec::new();
    for (i, input) in inspection.inputs.iter().enumerate() {
        let Some(round) = input.musig.as_ref() else {
            continue;
        };
        for p in faraday_psbt::musig::verified_rounds(c, psbt, i, round) {
            out.push((i, partial_name(&p), entry_of_partial(&p)));
        }
    }
    out
}
