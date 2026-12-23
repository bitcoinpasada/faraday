//! A transfer in parts being put together, and the code once it is whole (`main`'s `ScanState`
//! decoder and assembler, `qr_view::ur_feed`, `scan_key::read_code` and `ur_item`).

use faraday_codec::ur::{self, Decoder};
use faraday_crypto::Zeroizing;
use faraday_port::Text;
use faraday_qr::{Assembler, Transfer};

/// The decoder's and the assembler's parts of a scan: a multi-part UR, and BBQr and numbered
/// parts, being put together. Wiped when the scan ends or restarts (a code's parts may be a
/// seed): each wipes what it holds when dropped.
#[derive(Default)]
pub(crate) struct Parts {
    pub(crate) decoder: Decoder,
    pub(crate) assembler: Assembler,
}

impl Parts {
    /// Whether a transfer in parts is part-way through.
    pub(crate) fn busy(&self) -> bool {
        self.assembler.busy() || self.decoder.progress().is_some()
    }

    /// The share of a transfer in parts read so far, for the bar inside the viewfinder; `None`
    /// when no transfer in parts is under way.
    pub(crate) fn share(&self) -> Option<(usize, usize)> {
        let (have, of) = self
            .decoder
            .progress()
            .or_else(|| self.assembler.progress())?;
        (of > 0).then_some((have, of))
    }
}

/// How far a transfer in parts is, as the line under the picture says it: which kind of transfer,
/// how many parts of how many, and which are missing (numbered from 1, at most eight named).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Which kind of transfer.
    pub what: Which,
    /// The parts that are in.
    pub have: usize,
    /// The parts in all.
    pub total: usize,
    /// The parts not read yet; the line names the first eight.
    pub missing: Vec<usize>,
}

/// What kind of transfer in parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// Uniform Resources.
    Ur,
    /// BBQr.
    Bbqr,
    /// Specter's numbered text parts.
    Numbered,
}

impl From<Transfer> for Which {
    fn from(t: Transfer) -> Which {
        match t {
            Transfer::Bbqr => Which::Bbqr,
            Transfer::Numbered => Which::Numbered,
        }
    }
}

/// What one UR part did to the decoder.
pub(crate) enum UrFed {
    /// The message is whole; the decoder is left empty. `restarted` as for `More`.
    Whole {
        message: ur::Message,
        restarted: bool,
    },
    /// More parts are wanted. `restarted` when the part began another message, which replaced the
    /// one being read.
    More { restarted: bool },
}

/// One UR part into `decoder` (`docs/QR.md` §8 item 1). A part of another message starts that
/// message in an empty decoder, which takes the old one's place; one no decoder reads is refused
/// and leaves the message being read as it was. A message once whole is taken out, so the
/// decoder is empty for the next. `Err` is "not a part of a UR".
pub(crate) fn ur_feed(decoder: &mut Decoder, text: &str) -> Result<UrFed, ()> {
    let restarted = match decoder.receive(text) {
        Ok(_) => false,
        Err(ur::Error::Mismatch) => {
            let mut fresh = Decoder::new();
            if fresh.receive(text).is_err() {
                return Err(());
            }
            *decoder = fresh;
            true
        }
        Err(_) => return Err(()),
    };
    if decoder.is_complete() {
        return core::mem::take(decoder)
            .into_message()
            .map(|message| UrFed::Whole { message, restarted })
            .ok_or(());
    }
    Ok(UrFed::More { restarted })
}

/// The progress of the UR the decoder is reading.
pub(crate) fn ur_progress(decoder: &Decoder) -> Option<Progress> {
    let (have, total) = decoder.progress()?;
    Some(Progress {
        what: Which::Ur,
        have,
        total,
        missing: decoder.missing(),
    })
}

/// What a whole transfer is as a file: its name when it brought one, an extension, and the
/// bytes, in room that is wiped when dropped.
pub(crate) type Kept = faraday_intake::Kept;

/// What a whole UR message is as a file, or why not: `Ok(None)` is a type the registry does not
/// read (its name). A message to sign is signed as it is: bytes that are no text are refused by
/// `text_only`, as a single binary code is.
pub(crate) fn ur_kept(message: ur::Message, text_only: bool) -> Result<Kept, UrWhy> {
    Ok(match message {
        ur::Message::Psbt(p) => (None, "psbt", p),
        ur::Message::Bytes(b) => {
            if text_only && core::str::from_utf8(&b).is_err() {
                return Err(UrWhy::NotText);
            }
            faraday_intake::arrival(faraday_qr::classify_text(&Text::from_utf8_lossy(&b)))
        }
        ur::Message::Other { ur_type, cbor } => match faraday_qr::registry::read(&ur_type, &cbor) {
            Ok(Some(faraday_qr::registry::Read::Psbt(p))) => (None, "psbt", Zeroizing::new(p)),
            Ok(Some(faraday_qr::registry::Read::Keys(t)))
            | Ok(Some(faraday_qr::registry::Read::Descriptor(t))) => {
                (None, "txt", Zeroizing::new(t.into_bytes()))
            }
            Ok(None) => return Err(UrWhy::Unknown(ur_type)),
            Err(why) => return Err(UrWhy::Registry(why)),
        },
    })
}

/// What Transfer's Receive keeps of a whole UR message, and whether it is a secret the registry
/// refused as a private key or a seed (`main`'s `read_any`): a type this build does not read and a
/// registry shape it refuses are kept as the CBOR they carried, which the saved file no longer
/// shows to be a secret.
pub(crate) fn ur_received(message: ur::Message) -> (Kept, bool) {
    use faraday_qr::registry::{Error, Read};
    match message {
        ur::Message::Psbt(p) => ((None, "psbt", p), false),
        ur::Message::Bytes(b) => match core::str::from_utf8(&b) {
            Ok(t) => (faraday_intake::arrival(faraday_qr::classify_text(t)), false),
            Err(_) => ((None, "bin", b), false),
        },
        ur::Message::Other { ur_type, cbor } => match faraday_qr::registry::read(&ur_type, &cbor) {
            Ok(Some(Read::Psbt(p))) => ((None, "psbt", Zeroizing::new(p)), false),
            Ok(Some(Read::Keys(t) | Read::Descriptor(t))) => {
                ((None, "txt", Zeroizing::new(t.into_bytes())), false)
            }
            Err(Error::Private | Error::Seed) => ((None, "cbor", cbor), true),
            _ => ((None, "cbor", cbor), false),
        },
    }
}

/// Why a whole UR message is not taken.
pub(crate) enum UrWhy {
    /// Bytes that are no text, for a scanner that takes text.
    NotText,
    /// A UR type the registry does not read.
    Unknown(Text),
    /// The registry's refusal.
    Registry(faraday_qr::registry::Error),
}
