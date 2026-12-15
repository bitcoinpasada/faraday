//! A QR code read back off a drawn frame, as the next device's camera reads it: what the code
//! gives out is what a person scans, whatever the sheet holds.

use faraday_codec::ur::{Decoder, Message};

/// What the codes read so far gave.
#[derive(Debug, PartialEq, Eq)]
pub enum Given {
    /// No code stands in the frame.
    Nothing,
    /// One code of several, more to come.
    Part,
    /// A PSBT's bytes, whole.
    Psbt(Vec<u8>),
    /// A transaction's bytes, whole.
    Transaction(Vec<u8>),
    /// Anything else.
    Other,
}

/// Reads the codes frames show (`docs/QR.md` §1): a UR, one code or several in turn, or text.
#[derive(Default)]
pub struct CodeReader {
    ur: Decoder,
    texts: std::collections::BTreeSet<String>,
}

impl CodeReader {
    /// Costs a search of the frame. Reads the code drawn in `rgba`, `width` pixels wide.
    pub fn read(&mut self, rgba: &[u8], width: u16) -> Given {
        let luma: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[1]).collect();
        let width = usize::from(width);
        let height = luma.len().checked_div(width).unwrap_or(0);
        let found = faraday_codec::decode::decode_luma(crate::test_compute(), width, height, &luma);
        let Some(text) = found
            .first()
            .and_then(|d| core::str::from_utf8(&d.bytes).ok())
        else {
            return Given::Nothing;
        };
        self.texts.insert(text.to_string());
        if !faraday_codec::ur::is_ur(text) {
            return transaction(text);
        }
        if self.ur.receive(text).is_err() {
            return Given::Other;
        }
        match self.ur.message() {
            None => Given::Part,
            Some(Message::Psbt(bytes)) => Given::Psbt(bytes.to_vec()),
            Some(Message::Bytes(bytes)) => {
                core::str::from_utf8(bytes).map_or(Given::Other, transaction)
            }
            Some(_) => Given::Other,
        }
    }

    /// How many different codes were read.
    pub fn codes(&self) -> usize {
        self.texts.len()
    }
}

fn transaction(text: &str) -> Given {
    faraday_qr::transaction_hex(text).map_or(Given::Other, Given::Transaction)
}
