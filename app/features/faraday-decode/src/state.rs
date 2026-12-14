use faraday_kernel::{AtLock, FileId, Flow, plain_at_lock};
use faraday_psbt::Psbt;
use faraday_text::Text;

use crate::tx::{Decoded, Source};
use crate::{DecodeFlow, NonceFlow, SignerFlow};

/// A transaction on show.
pub(crate) struct Shown {
    pub decoded: Decoded,
    pub show_hex: bool,
    /// The transaction's bytes as hex in groups of sixteen, worked out once when it is decoded
    /// (`docs/spec/03` rule A18): `present` only reads it.
    pub hex: Text,
    /// The PSBTs of Files still being read, for a finished transaction's amounts going in.
    pub waiting: Vec<FileId>,
    /// The PSBTs of Files read so far (name and PSBT), the source of those amounts.
    pub psbts: Vec<(Source, Psbt)>,
}

impl Shown {
    /// Costs a serialization and a hex encoding of the whole transaction.
    pub(crate) fn new(decoded: Decoded) -> Shown {
        let hex = spaced(
            faraday_crypto::hex::encode_string(&faraday_bip::bitcoin::consensus::serialize(
                &decoded.tx,
            ))
            .as_str(),
        );
        Shown {
            decoded,
            show_hex: false,
            hex,
            waiting: Vec::new(),
            psbts: Vec::new(),
        }
    }
}

/// Hex in groups of sixteen, so a long run wraps.
fn spaced(hex: &str) -> Text {
    let mut out = Text::with_room(hex.len() + hex.len() / 16);
    for (i, c) in hex.as_bytes().chunks(16).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&Text::from_utf8_lossy(c));
    }
    out
}

// A transaction is public data; a lock drops it with the `Option` that holds it.
plain_at_lock!(Shown);

/// Decode's state: its flow, whose field's text and transaction on show go at a lock.
#[derive(AtLock)]
pub struct State {
    #[lock(session)]
    pub(crate) flow: Flow<DecodeFlow>,
    /// Check a signer's flow: kept until a lock, as Decode's is.
    #[lock(session)]
    pub(crate) signer: Flow<SignerFlow>,
    /// The Nonce check's flow: kept until a lock, as Check a signer's is.
    #[lock(session)]
    pub(crate) nonce: Flow<NonceFlow>,
}

impl State {
    /// The Guide's section of the card Decode a transaction stands at.
    #[must_use]
    pub fn decode_guide_part(&self) -> Option<&'static str> {
        self.flow.guide_part()
    }

    /// The Guide's section of the card Check a signer stands at.
    #[must_use]
    pub fn signer_guide_part(&self) -> Option<&'static str> {
        self.signer.guide_part()
    }

    /// The Guide's section of the card the Nonce check stands at.
    #[must_use]
    pub fn nonce_guide_part(&self) -> Option<&'static str> {
        self.nonce.guide_part()
    }

    /// The flow the page shows.
    #[cfg(test)]
    pub(crate) fn flow(&self) -> &DecodeFlow {
        self.flow.inner()
    }
}
